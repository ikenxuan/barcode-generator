use super::*;
use bargen_lib::readers::SourceSheet;

const LABELS: [&str; 5] = ["Demo data", "Worst case", "Empty", "One", "1,000 rows"];
const LAST: &str = "target/break-ui-selection";

pub fn active() -> bool {
    std::env::args().any(|arg| arg == "--break-ui")
}

pub fn last() -> usize {
    std::env::var("BARGEN_CASE")
        .ok()
        .or_else(|| fs::read_to_string(LAST).ok())
        .and_then(|text| text.parse().ok())
        .filter(|index: &usize| *index < LABELS.len())
        .unwrap_or_default()
}

pub fn window_size(default: Size<Pixels>) -> Size<Pixels> {
    if !active() {
        return default;
    }
    let Ok(width) = std::env::var("BARGEN_WIDTH") else {
        return default;
    };
    size(
        px(width.parse::<f32>().unwrap_or(1160.).clamp(320., 2560.)),
        default.height,
    )
}

pub fn scale_text(theme: &mut Theme) {
    if active() && std::env::var_os("BARGEN_LARGE_TEXT").is_some() {
        theme.font_size = px(30.);
    }
}

fn fixture(index: usize) -> SourceBook {
    let worst = index == 1;
    let path = if worst {
        "Northwind Industries Holdings — 东南亚配送中心 2026 年 12 月底库存交接清单（终审修订版）— 不含退货及调拨.csv"
    } else {
        "仓库拣货清单.csv"
    };
    let unusual = [
        [
            "NW-2026-SEA-SG-INV-0000452389-REVISED-DECEMBER",
            "",
            "Aleksandra Wiśniewska-Kowalczyk",
            "1,284",
        ],
        [
            "bartholomew.fitzgerald@northwind-industries-holdings.example.com",
            "",
            "Jo",
            "0",
        ],
        ["7", "", "李", "1"],
        ["", "", "", ""],
        [
            "深圳·前海保税仓 🇨🇳 📦",
            "",
            "คลังสินค้ากรุงเทพมหานคร",
            "-12,840.90",
        ],
        ["فاتورة-٢٠٢٦ / SKU-009", "", "מחסן תל אביב", "١٢٣"],
        [
            "https://northwind.example.com/logistics/shipments/2026/12?warehouse=singapore&tracking=NW4801026842",
            "",
            "返回地址",
            "99,999,999",
        ],
        ["00000000000000000000000001", "", "箱\n整托", "0.00001"],
        [
            "00000000000000000000000001",
            "",
            "重复条码",
            "9999999999999999999",
        ],
    ];
    let rows = match index {
        1 => unusual
            .into_iter()
            .map(|row| row.into_iter().map(String::from).collect())
            .collect(),
        2 => Vec::new(),
        _ => (1..=match index {
            3 => 1,
            4 => 1000,
            _ => 18,
        })
            .map(|row| {
                vec![
                    format!("SKU-{row:06}"),
                    String::new(),
                    ["亚麻 · 米白", "灯芯绒 · 深灰", "棉布 · 海蓝"][row % 3].into(),
                    (row * 7).to_string(),
                ]
            })
            .collect(),
    };
    let mut sheets = vec![SourceSheet {
        name: if worst {
            "华南物流中心跨境零售仓库十二月份批次核对与库存调整明细表（终稿）"
        } else {
            "商品"
        }
        .into(),
        rows,
    }];
    if worst {
        for name in [
            "A",
            "香港 ✈️ 曼谷",
            "الشحن",
            "München 🇩🇪",
            "退回",
            "未分配",
            "北美配送中心",
        ] {
            sheets.push(SourceSheet {
                name: name.into(),
                rows: vec![vec!["A".into()]],
            });
        }
    }
    SourceBook {
        path: path.into(),
        sheets,
    }
}

impl Workspace {
    pub(super) fn choose_fixture(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.fixture = Some(index);
        let _ = fs::write(LAST, index.to_string());
        self.present(fixture(index), window, cx);
    }

    pub(super) fn fixture_bar(&self, selected: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let mut bar = h_flex()
            .id("stress")
            .max_w_full()
            .rounded_lg()
            .bg(rgb(0xdce0e4))
            .overflow_x_scroll()
            .p_1();
        for (index, label) in LABELS.into_iter().enumerate() {
            bar = bar.child(
                div()
                    .id(("fixture", index))
                    .flex_shrink_0()
                    .cursor_pointer()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .text_size(px(11.))
                    .text_color(rgb(0x192028))
                    .when(index == selected, |item| item.bg(rgb(0xffffff)))
                    .child(label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.choose_fixture(index, window, cx)
                    })),
            );
        }
        h_flex()
            .w_full()
            .justify_center()
            .flex_shrink_0()
            .p_1()
            .child(bar)
    }
}

#[cfg(test)]
mod tests {
    use super::{Settings, fixture, sheet};
    #[test]
    fn same_data_boundary_for_every_extreme() {
        for (index, length) in [18, 9, 0, 1, 1000].into_iter().enumerate() {
            let book = fixture(index);
            assert_eq!(book.sheets[0].rows.len(), length);
            let settings = Settings::default();
            assert_eq!(
                settings.validate(&book.sheets[0], true).is_ok(),
                length != 0
            );
            for row in book.sheets[0].rows.iter().take(12) {
                let preview = sheet::render_barcode(&row[0], &settings);
                if index != 1 {
                    assert!(preview.is_ok());
                }
            }
        }
    }
}
