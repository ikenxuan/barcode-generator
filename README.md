# 条码生成器 · Bargen

## 功能

从 Excel、ODS 或 UTF-8 CSV 文件中选一列数据，批量生成条形码或二维码。文件在本机处理。

- 支持 Code 128、EAN-13、EAN-8、UPC-A、Code 39、ITF、ITF-14 和 QR 码。数据含中文时，请用 QR 码。
- 可直接编辑单元格、调整条码样式并实时预览。
- 将条码插入当前工作表，另存为 Excel 文件，或按行导出 PNG 图片。不会覆盖源文件。

## 开发与贡献

项目使用 Rust 和 [GPUI](https://gpui.rs/docs/)。安装 Rust stable 和系统构建工具后，在项目根目录运行 `cargo run --locked`。Ubuntu 用户可参考[依赖清单](.github/workflows/build.yml#L47)。

提交 PR 时请说明改动和验证方法。提交前运行以下检查：

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```
