# 表格读取与条码生成基准

2026-12-31，在同一台 Windows 11 专业版 x64 电脑上测试（Intel Core i7-13620H，16 个逻辑处理器，Rust 1.100.0）。先在重构前运行 `v2.0.0`（`0792ff9`）的原始 `perf`，保留旧程序和输入文件。重构后用这个旧程序与新版交替复测，避免把两次测试期间机器负载变化当成重构收益。

## 结果

单位为毫秒，越小越好。**变化**基于交替复测的总耗时中位数，即 `新版 / 旧版 − 1`。重构前单独初测只作参照。两版每轮的成功、失败、跳过行数均一致。

| 输入 → 输出 | 重构前初测 | 配对旧版 | 配对新版 | 变化 | 成功 / 失败 / 跳过 |
|---|---:|---:|---:|---:|---:|
| `catalog.xlsx` → Excel | 285.450 | 263.570 | 266.999 | +1.3% | 2,000 / 0 / 0 |
| `orders.csv` → Excel | 250.700 | 236.730 | 205.767 | −13.1% | 1,000 / 0 / 0 |
| `stock.ods` → Excel | 71.293 | 63.975 | 64.380 | +0.6% | 512 / 0 / 0 |
| `mixed.csv` → Excel | 66.273 | 60.888 | 26.315 | −56.8% | 300 / 100 / 100 |
| `warehouse.csv` → PNG | 892.540 | 631.960 | 432.645 | −31.5% | 1,000 / 0 / 0 |

新版五项的读取时间都更短。两项 Excel 回退发生在生成与写入阶段：双表 XLSX 总耗时增加约 3.4 ms，ODS 增加约 0.4 ms。样本只有三轮，尤其是旧版 PNG 落盘耗时波动较大，不据此推断稳定的加速比。结果仅覆盖**文件读取、编码、嵌入和保存**，不测应用启动、窗口绘制、滚动帧率或内存峰值，不能直接归因于 GPUI。

| 输入 | 读取旧 / 新 | 生成旧 / 新 | 旧版总耗时（按轮次） | 新版总耗时（按轮次） |
|---|---:|---:|---|---|
| `catalog.xlsx` | 8.570 / 4.032 | 255.000 / 262.777 | 260.590 · 263.570 · 264.060 | 266.999 · 270.597 · 264.582 |
| `orders.csv` | 11.620 / 3.159 | 225.210 / 202.634 | 236.730 · 235.710 · 240.020 | 208.128 · 204.471 · 205.767 |
| `stock.ods` | 2.135 / 0.757 | 61.840 / 63.512 | 61.403 · 67.290 · 63.975 | 58.724 · 64.628 · 64.380 |
| `mixed.csv` | 1.451 / 0.397 | 59.450 / 25.918 | 60.888 · 60.381 · 63.633 | 31.186 · 25.726 · 26.315 |
| `warehouse.csv` | 103.420 / 28.743 | 526.850 / 403.902 | 631.960 · 1,133.420 · 580.480 | 431.944 · 433.719 · 432.645 |

## 数据与计时口径

全部样本使用第一张工作表、A 列、默认 Code 128 和默认样式，跳过第一行表头，从第 2 行起处理，Excel 输出列为 B。行数上限仅限制生成范围，不减少文件读取量。

- `catalog.xlsx`：两张各 2,000 行 × 3 列的工作表，带格式表头、文本编号和数字。第一张全部生成，保留第二张。
- `orders.csv`：10,000 行 × 6 列，含 16 位前导零编号、带逗号字段和小数。前 1,000 行写入 Excel。
- `stock.ods`：OpenDocument 表格，512 行 × 1 列，全部生成，新增 B 列。
- `mixed.csv`：500 条记录，有 UTF-8 BOM、CRLF、引号内换行、缺列和中文。100 行空值跳过，100 行中文不能用 Code 128 编码，属预期失败；其余 300 行成功。
- `warehouse.csv`：100,000 行 × 6 列，取前 1,000 行，各写一个 PNG。不是生成十万张图片。

每个文件、每个版本单独起进程。第 0 轮预热不计，配对第 1、3 轮旧版先跑，第 2 轮新版先跑。旧版读取为 `read_workbook` 加 `read_sheet`，新版读取为 `read_source` 加取首张表。生成阶段由两版各自的生成入口计时，包含保存文件。每一轮先相加得到总时间，再分别取读取、生成及总时间的中位数，所以两列阶段中位数相加不一定等于总时间中位数。

## 复现（PowerShell）

在新版仓库根目录执行。新版 `benchmarks` 配置对齐旧版 release 的 LTO、单个 codegen unit 和 `panic = "abort"`，不构建桌面层。样本只需生成一次，后续运行会覆盖 `target/bench-data` 下的测试输出。

```powershell
cargo build --locked --profile benchmarks --no-default-features --example fixtures --example perf
$fixtures = '.\target\benchmarks\examples\fixtures.exe'
$native = '.\target\benchmarks\examples\perf.exe'
& $fixtures
& $fixtures $native
```

如需新旧配对，将 `v2.0.0` 的源码解压到另一个目录，按旧版要求准备构建环境。把示例中的 `..\bargen-v2.0.0` 替换为该目录。不要切换或覆盖正在开发的工作区。

```powershell
cargo build --release --locked --manifest-path ..\bargen-v2.0.0\src-tauri\Cargo.toml --example perf --target-dir .\target\legacy
$legacy = '.\target\legacy\release\examples\perf.exe'
& $fixtures $native $legacy | Tee-Object -FilePath .\target\paired.log
```

样本与轮次控制见 [fixtures.rs](../examples/fixtures.rs)，新版计时入口见 [perf.rs](../examples/perf.rs)。成功数相同并不能证明每个像素、单元格都相同；预览与 PNG 像素一致性、工作簿保留和容错另有 [集成测试](../tests/generation.rs) 和 [渲染测试](../src/barcode.rs)。
