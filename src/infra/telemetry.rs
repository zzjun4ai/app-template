use chrono::Local;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::EnvFilter;

static LOG_GUARD: OnceLock<WorkerGuard> = OnceLock::new();

/// 初始化按日滚动日志，并安装未捕获 Panic 报告钩子
pub fn init_telemetry(logs_dir: &Path) {
    let _ = std::fs::create_dir_all(logs_dir);
    cleanup_old_logs(logs_dir, 7);

    let file_appender = tracing_appender::rolling::daily(logs_dir, "app.log");
    let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);
    let _ = LOG_GUARD.set(guard);

    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,zzjun4ai_template_desktop=debug"));

    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(non_blocking)
        .with_ansi(false)
        .try_init();

    install_panic_hook(logs_dir.to_path_buf());
}

fn install_panic_hook(logs_dir: PathBuf) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let ts = Local::now().format("%Y%m%d-%H%M%S");
        let crash_path = logs_dir.join(format!("crash-{ts}.log"));
        let report = format!(
            "Panic at {}\n{}\nBacktrace:\n{}\n",
            Local::now().to_rfc3339(),
            info,
            std::backtrace::Backtrace::force_capture()
        );
        let _ = std::fs::write(&crash_path, report);
        previous(info);
    }));
}

fn cleanup_old_logs(logs_dir: &Path, keep_days: u64) {
    let Ok(entries) = std::fs::read_dir(logs_dir) else {
        return;
    };
    let max_age = std::time::Duration::from_secs(keep_days.saturating_mul(86_400));
    let now = std::time::SystemTime::now();
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if let Ok(modified) = meta.modified()
            && let Ok(age) = now.duration_since(modified)
            && age > max_age
        {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
