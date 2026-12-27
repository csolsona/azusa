use std::{
	ffi::OsStr,
	fs::{self, File},
	io,
	path::{Path, PathBuf},
};

const KEEP_LOGS: usize = 50;

pub fn init() {
	let default_filter = if cfg!(debug_assertions) {
		"azusa=debug"
	} else {
		"azusa=info"
	};

	let mut builder =
		env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(default_filter));

	if !cfg!(debug_assertions)
		&& let Some(dir) = log_dir()
		&& let Ok(file) = open_log_file(&dir)
	{
		builder.target(env_logger::Target::Pipe(Box::new(file)));
	}

	builder.init();

	if !cfg!(debug_assertions)
		&& let Some(dir) = log_dir()
		&& let Err(error) = remove_old_logs(&dir, KEEP_LOGS)
	{
		log::warn!("removing old logs failed: {error}");
	}

	let default_hook = std::panic::take_hook();
	std::panic::set_hook(Box::new(move |info| {
		log::error!("{info}\n{}", std::backtrace::Backtrace::force_capture());
		default_hook(info);
	}));
}

fn log_dir() -> Option<PathBuf> {
	let dirs = directories::ProjectDirs::from("", "", "Azusa")?;
	let dir = dirs.state_dir().unwrap_or(dirs.data_local_dir());
	Some(dir.to_path_buf())
}

fn open_log_file(dir: &Path) -> io::Result<File> {
	fs::create_dir_all(dir)?;

	let name = format!(
		"azusa_{}.log",
		jiff::Timestamp::now().strftime("%Y-%m-%dT%H-%M-%S")
	);

	File::create(dir.join(name))
}

/// Deletes all but the `keep` newest log files in `dir`.
fn remove_old_logs(dir: &Path, keep: usize) -> io::Result<()> {
	let mut logs: Vec<PathBuf> = fs::read_dir(dir)?
		.filter_map(Result::ok)
		.map(|entry| entry.path())
		.filter(|path| {
			path.extension() == Some(OsStr::new("log"))
				&& path
					.file_name()
					.and_then(|name| name.to_str())
					.is_some_and(|name| name.starts_with("azusa_"))
		})
		.collect();

	// Names embed the date, so sorting them sorts by age
	logs.sort();

	let old = logs.len().saturating_sub(keep);
	for path in &logs[..old] {
		fs::remove_file(path)?;
	}

	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn removes_only_the_oldest_logs() -> io::Result<()> {
		let dir = std::env::temp_dir().join("azusa_remove_old_logs_test");
		let _ = fs::remove_dir_all(&dir);
		fs::create_dir_all(&dir)?;

		for day in 1..=7 {
			File::create(dir.join(format!("azusa_2026-01-0{day}T00-00-00.log")))?;
		}
		File::create(dir.join("notes.txt"))?;

		remove_old_logs(&dir, 5)?;

		let mut left = fs::read_dir(&dir)?
			.map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
			.collect::<io::Result<Vec<_>>>()?;
		left.sort();
		fs::remove_dir_all(&dir)?;

		assert_eq!(left.len(), 6);
		assert_eq!(left[0], "azusa_2026-01-03T00-00-00.log");
		assert!(left.contains(&"notes.txt".to_owned()));
		Ok(())
	}
}
