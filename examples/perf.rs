use bargen_lib::{
    export::generate,
    grid::Edits,
    model::{Destination, Settings},
    readers::read_source,
};
use std::{path::Path, time::Instant};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    let path = args
        .get(1)
        .ok_or("用法: perf <文件> [数据行数上限] [--png]")?;
    let parent = Path::new(path).parent().unwrap_or(Path::new("."));
    let destination = if args.iter().any(|arg| arg == "--png") {
        Destination::Png(parent.join("perf-png"))
    } else {
        Destination::Excel(parent.join("perf-out.xlsx"))
    };
    let settings = Settings {
        start_row: 2,
        end_row: args
            .get(2)
            .and_then(|arg| arg.parse::<usize>().ok())
            .map(|limit| limit + 1),
        ..Settings::default()
    };
    let start = Instant::now();
    let book = read_source(path)?;
    let sheet = book.sheet(0)?;
    let loaded = start.elapsed();
    let export = Instant::now();
    let result = generate(&book, 0, &Edits::new(), &settings, destination, |_| {})?;
    let generated = export.elapsed();
    println!(
        "{path} {}x{} load={:.3}ms generate={:.3}ms total={:.3}ms rows={} success={} failed={} degraded={}",
        sheet.rows.len(),
        sheet.width(),
        loaded.as_secs_f64() * 1000.,
        generated.as_secs_f64() * 1000.,
        (loaded + generated).as_secs_f64() * 1000.,
        result.total_rows,
        result.success,
        result.failed.len(),
        result.degraded
    );
    Ok(())
}
