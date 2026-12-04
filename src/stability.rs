use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_CRASH_LOG_BYTES: u64 = 1024 * 1024;

pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let location = info.location().map_or_else(
            || "unknown".to_owned(),
            |location| {
                format!(
                    "{}:{}:{}",
                    location.file(),
                    location.line(),
                    location.column()
                )
            },
        );
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("non-string panic payload");
        let line = format!("[{location}] {message}\n");
        eprintln!("BongoCat panic: {line}");
        if let Err(error) = append_crash_log(&line) {
            eprintln!("写入崩溃日志失败: {error}");
        }
    }));
}

fn crash_log_path() -> PathBuf {
    crate::config::config_path().with_file_name("crash.log")
}

fn append_crash_log(message: &str) -> std::io::Result<()> {
    append_crash_log_to(&crash_log_path(), message)
}

fn append_crash_log_to(path: &std::path::Path, message: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    if fs::metadata(path).is_ok_and(|metadata| metadata.len() >= MAX_CRASH_LOG_BYTES) {
        let previous = path.with_file_name("crash.previous.log");
        let _ = fs::rename(path, previous);
    }
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs());
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(
        file,
        "BongoCat v{} timestamp={timestamp}",
        env!("CARGO_PKG_VERSION")
    )?;
    file.write_all(message.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crash_log_writes_version_timestamp_and_message() {
        let root = std::env::temp_dir().join(format!(
            "bongo-cat-crash-log-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("crash.log");
        append_crash_log_to(&path, "panic message\n").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(env!("CARGO_PKG_VERSION")));
        assert!(text.contains("timestamp="));
        assert!(text.contains("panic message"));
        std::fs::remove_dir_all(root).ok();
    }
}
