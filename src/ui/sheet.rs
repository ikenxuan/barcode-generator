use super::*;
use bargen_lib::{barcode, grid::Cell, readers::SourceSheet};
use gpui_component::{
    menu::PopupMenu,
    table::{Column, TableDelegate},
};
use std::{collections::VecDeque, ops::Range};

type Preview = Result<Arc<RenderImage>, String>;

fn row_number_width(rows: usize, font_size: Pixels) -> Pixels {
    let digits = rows.max(1).ilog10() + 1;
    (font_size * (digits as f32 * 0.66).max(2.) + px(28.)).max(px(68.))
}

fn initial_width<'data>(values: impl Iterator<Item = &'data str>, font_size: Pixels) -> Pixels {
    let digits = values
        .take(32)
        .filter(|value| {
            value.len() <= 32
                && !value.starts_with("00")
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || b"+-.,".contains(&byte))
        })
        .map(str::len)
        .max()
        .unwrap_or(0);
    (font_size * (digits as f32 * 0.66).max(7.) + px(28.)).max(px(166.))
}

pub(super) fn render_barcode(text: &str, settings: &Settings) -> Preview {
    let mut pixels = barcode::render_image(text, settings.format, &settings.style)?;
    if pixels.width() > 2048 || pixels.height() > 512 {
        let scale = (2048. / pixels.width() as f32).min(512. / pixels.height() as f32);
        pixels = image::imageops::resize(
            &pixels,
            (pixels.width() as f32 * scale) as u32,
            (pixels.height() as f32 * scale) as u32,
            image::imageops::FilterType::Triangle,
        );
    }
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Ok(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
}

pub(super) struct Grid {
    owner: WeakEntity<Workspace>,
    pub book: Arc<SourceBook>,
    pub index: usize,
    pub histories: Vec<History>,
    pub settings: Settings,
    visible_rows: Range<usize>,
    cache: VecDeque<(String, Preview)>,
}

impl Grid {
    pub fn new(owner: WeakEntity<Workspace>, book: SourceBook, settings: Settings) -> Self {
        let histories = (0..book.sheets.len()).map(|_| History::default()).collect();
        Self {
            owner,
            book: Arc::new(book),
            index: 0,
            histories,
            settings,
            visible_rows: 0..0,
            cache: VecDeque::new(),
        }
    }

    pub fn sheet(&self) -> &SourceSheet {
        &self.book.sheets[self.index]
    }

    pub fn cell(&self, row: usize, column: usize) -> &str {
        grid::value(
            self.sheet(),
            &self.histories[self.index].edits,
            (row, column),
        )
    }

    pub fn column_number(&self, column: usize) -> usize {
        if column > self.sheet().width() {
            self.settings.output_column
        } else {
            column
        }
    }

    pub fn clear_cache(&mut self, window: &mut Window) {
        for (_, entry) in self.cache.drain(..) {
            if let Ok(image) = entry {
                let _ = window.drop_image(image);
            }
        }
    }

    pub fn configure(&mut self, settings: &Settings, window: &mut Window) {
        if settings.format != self.settings.format || settings.style != self.settings.style {
            self.clear_cache(window);
        }
        self.settings = settings.clone();
    }

    pub fn preview(&mut self, row: usize, window: &mut Window) -> Preview {
        let text = self.cell(row, self.settings.data_column - 1);
        if text.trim().is_empty() {
            return Err("此行数据为空，将自动跳过".into());
        }
        if let Some((_, image)) = self.cache.iter().find(|(key, _)| key == text) {
            return image.clone();
        }
        let image = render_barcode(text, &self.settings);
        self.cache.push_back((text.to_owned(), image.clone()));
        if self.cache.len() > 48
            && let Some((_, Ok(image))) = self.cache.pop_front()
        {
            let _ = window.drop_image(image);
        }
        image
    }
}

impl TableDelegate for Grid {
    fn columns_count(&self, _: &App) -> usize {
        self.sheet().width() + 1 + usize::from(self.settings.output_column > self.sheet().width())
    }

    fn rows_count(&self, _: &App) -> usize {
        self.sheet().rows.len()
    }

    fn column(&self, column: usize, cx: &App) -> Column {
        let font_size = cx.theme().font_size;
        if column == 0 {
            return Column::new("row", "#")
                .width(row_number_width(self.sheet().rows.len(), font_size))
                .fixed_left()
                .resizable(false);
        }
        let number = self.column_number(column);
        let name = column_letter(number as u32);
        let width = if number == self.settings.output_column {
            px(210.)
        } else {
            let values = (0..self.sheet().rows.len()).map(|row| self.cell(row, number - 1));
            initial_width(values, font_size)
        };
        Column::new(name.clone(), name).width(width)
    }

    fn visible_rows_changed(
        &mut self,
        rows: Range<usize>,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) {
        self.visible_rows = rows;
    }

    fn fit_column(
        &mut self,
        column: usize,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> Option<Pixels> {
        if column == 0 || self.column_number(column) == self.settings.output_column {
            return None;
        }
        let font_size = cx.theme().font_size;
        let mut style = window.text_style();
        style.font_family = cx.theme().font_family.clone();
        let mut width = font_size * 5. + px(24.);
        for row in self.visible_rows.clone() {
            let cell = (row, column - 1);
            let value = self.cell(cell.0, cell.1);
            if value.len() > 1024 {
                return Some(px(1200.));
            }
            style.font_weight = if self.histories[self.index].edits.contains_key(&cell) {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            };
            let line = window.text_system().layout_line(
                value.replace(['\n', '\r'], " "),
                font_size,
                &[style.to_run(value.len())],
                None,
            );
            width = width.max(line.width + px(4.));
        }
        Some(width)
    }

    fn render_th(
        &mut self,
        column: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        if column == 0 {
            return div()
                .text_color(cx.theme().muted_foreground)
                .child("行号")
                .into_any_element();
        }
        let number = self.column_number(column);
        let name = column_letter(number as u32);
        let data = number == self.settings.data_column;
        let output = number == self.settings.output_column;
        let owner = self.owner.clone();
        let existing = number <= self.sheet().width();
        let title = if data {
            format!("{name}   数据")
        } else if output {
            format!("{name}   条码")
        } else {
            name.clone()
        };
        Button::new(("column", column))
            .ghost()
            .small()
            .label(title)
            .icon(Icon::new(Glyph::ChevronDown))
            .when(data || output, |button| {
                button.text_color(cx.theme().primary)
            })
            .tooltip("选择数据列或条码输出列")
            .dropdown_menu(move |mut menu, _, _| {
                for (label, field) in [("设为数据列", Field::Data), ("设为输出列", Field::Output)]
                {
                    if matches!(field, Field::Data) && !existing {
                        continue;
                    }
                    let owner = owner.clone();
                    let name = name.clone();
                    menu = menu.item(PopupMenuItem::new(label).on_click(move |_, window, cx| {
                        let _ = owner.update(cx, |this, cx| {
                            this.set_field(field, name.clone(), window, cx)
                        });
                    }));
                }
                menu
            })
            .into_any_element()
    }

    fn render_td(
        &mut self,
        row: usize,
        column: usize,
        window: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let content = h_flex().size_full().text_base().overflow_hidden();
        if column == 0 {
            return content
                .text_color(cx.theme().muted_foreground)
                .child((row + 1).to_string());
        }
        if self.column_number(column) == self.settings.output_column
            && self.settings.includes(row)
            && self.settings.data_column != self.settings.output_column
        {
            if self
                .cell(row, self.settings.data_column - 1)
                .trim()
                .is_empty()
            {
                return content
                    .text_color(cx.theme().muted_foreground)
                    .child("跳过");
            }
            return match self.preview(row, window) {
                Ok(image) => content
                    .justify_center()
                    .py_1()
                    .child(img(image).size_full().object_fit(ObjectFit::Contain)),
                Err(message) => content
                    .text_color(cx.theme().danger)
                    .gap_1()
                    .child(Icon::new(Glyph::CircleAlert).small())
                    .child(div().truncate().child(message)),
            };
        }
        let edited = self.histories[self.index]
            .edits
            .contains_key(&(row, column - 1));
        content
            .when(edited, |content| {
                content
                    .text_color(cx.theme().primary)
                    .font_weight(FontWeight::SEMIBOLD)
            })
            .child(view::identifier("cell-value", self.cell(row, column - 1)))
    }

    fn cell_label(&self, row: usize, column: usize, _: &App) -> Option<SharedString> {
        Some(if column == 0 {
            (row + 1).to_string().into()
        } else {
            self.cell(row, column - 1).to_owned().into()
        })
    }

    fn context_menu(
        &mut self,
        row: usize,
        mut menu: PopupMenu,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> PopupMenu {
        let table = cx.weak_entity();
        for (text, action) in [
            ("编辑单元格", EditAction::Edit),
            ("复制", EditAction::Copy),
            ("粘贴", EditAction::Paste),
            ("清空", EditAction::Delete),
        ] {
            let owner = self.owner.clone();
            let table = table.clone();
            menu = menu.item(PopupMenuItem::new(text).on_click(move |_, window, cx| {
                let position = table
                    .upgrade()
                    .and_then(|table| table.read(cx).right_clicked_cell())
                    .unwrap_or((row, 1));
                let _ = owner.update(cx, |this, cx| this.edit(action, Some(position), window, cx));
            }));
        }
        menu
    }
}

#[derive(Clone, Copy)]
pub(super) enum EditAction {
    Edit,
    Copy,
    Paste,
    Delete,
    Undo,
    Redo,
}

impl Workspace {
    pub(super) fn edit(
        &mut self,
        action: EditAction,
        position: Option<Cell>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use EditAction::*;
        let Some(table) = &self.table else {
            return;
        };
        if self.progress.is_some() {
            return;
        }
        let state = table.read(cx);
        let grid = state.delegate();
        let target = position.or_else(|| state.selected_cell());
        let (row, column) = target.unwrap_or((0, 0));
        if !matches!(action, Undo | Redo) && (column == 0 || column > grid.sheet().width()) {
            return;
        }
        let (rows, columns) = state
            .selected_cells()
            .filter(|(rows, cols)| rows.contains(&row) && cols.contains(&column))
            .unwrap_or((row..row + 1, column..column + 1));
        let columns = columns.start.max(1)..columns.end.min(grid.sheet().width() + 1);
        match action {
            Edit => {
                let initial = grid.cell(row, column - 1).to_owned();
                let input = cx.new(|cx| InputState::new(window, cx).default_value(initial));
                let table = table.clone();
                let title = format!("编辑 {}{}", column_letter(column as u32), row + 1);
                window.open_alert_dialog(cx, move |dialog, _, _| {
                    let input = input.clone();
                    let table = table.clone();
                    dialog
                        .title(title.clone())
                        .child(Input::new(&input))
                        .button_props(buttons("应用"))
                        .on_ok(move |_, _, cx| {
                            let value = input.read(cx).value().to_string();
                            table.update(cx, |state, cx| {
                                let grid = state.delegate_mut();
                                grid.histories[grid.index].apply(
                                    &grid.book.sheets[grid.index],
                                    Edits::from([((row, column - 1), value)]),
                                );
                                let _ = grid.owner.update(cx, |_, cx| cx.notify());
                                cx.notify();
                            });
                            true
                        })
                });
                return;
            }
            Copy => {
                let text = grid::copy(
                    grid.sheet(),
                    &grid.histories[grid.index].edits,
                    rows,
                    columns.start - 1..columns.end - 1,
                );
                cx.write_to_clipboard(ClipboardItem::new_string(text));
            }
            _ => {
                let result = table.update(cx, |state, cx| {
                    let grid = state.delegate_mut();
                    let sheet = &grid.book.sheets[grid.index];
                    let history = &mut grid.histories[grid.index];
                    match action {
                        Undo | Redo => history.step(sheet, matches!(action, Redo)),
                        Paste => {
                            if let Some(text) =
                                cx.read_from_clipboard().and_then(|item| item.text())
                            {
                                history.paste(sheet, (row, column - 1), &text)?;
                            }
                        }
                        Delete => {
                            let changes = rows
                                .flat_map(|row| {
                                    columns
                                        .clone()
                                        .map(move |column| ((row, column - 1), String::new()))
                                })
                                .collect();
                            history.apply(sheet, changes);
                        }
                        _ => (),
                    }
                    cx.notify();
                    Ok::<_, String>(())
                });
                if let Err(message) = result {
                    alert(&message, window, cx);
                }
            }
        }
        cx.notify();
    }

    pub(super) fn key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use EditAction::*;
        if window.has_active_dialog(cx) {
            return;
        }
        let stroke = &event.keystroke;
        let command = stroke.modifiers.control || stroke.modifiers.platform;
        let key = stroke.key.as_str();
        if command && key == "o" {
            self.pick(window, cx);
        } else if command && key == "s" {
            self.output(stroke.modifiers.shift, window, cx);
        } else if self
            .table
            .as_ref()
            .is_some_and(|table| table.focus_handle(cx).contains_focused(window, cx))
        {
            let action = match (command, key) {
                (true, "c") => Copy,
                (true, "v") => Paste,
                (true, "z") if !stroke.modifiers.shift => Undo,
                (true, "y" | "z") => Redo,
                (false, "backspace" | "delete") => Delete,
                (false, "enter" | "f2") => Edit,
                _ => return,
            };
            self.edit(action, None, window, cx);
        } else {
            return;
        }
        cx.stop_propagation();
        window.prevent_default();
    }
}

#[cfg(test)]
mod tests {
    use super::{initial_width, px, row_number_width};

    #[test]
    fn numeric_values_and_large_text_have_room() {
        let quantities = ["数量", "-12,840.90", "9999999999999999999"];
        for font_size in [px(15.), px(30.)] {
            let width = initial_width(quantities.into_iter(), font_size);
            assert!(width >= font_size * (19. * 0.64) + px(24.));
            assert!(row_number_width(1_048_576, font_size) >= font_size * (7. * 0.64) + px(24.));
        }
        assert!(initial_width(["SKU-000018"].into_iter(), px(30.)) >= px(230.));
    }

    #[test]
    fn initial_sizing_is_bounded_for_long_identifiers_and_tall_sheets() {
        let values = [
            "00000000000000000000000001",
            "bartholomew.fitzgerald@example.com",
        ];
        let sample = values
            .into_iter()
            .cycle()
            .take(32)
            .chain(std::iter::once_with(|| panic!("sample exhausted")));
        assert_eq!(initial_width(sample, px(15.)), px(166.));
        assert_eq!(row_number_width(18, px(15.)), px(68.));
    }
}
