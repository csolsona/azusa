use std::sync::mpsc;

use eframe::egui;

/// Runs `work` in a background thread and repaints the UI when its result is ready.
pub fn spawn<T: Send + 'static>(
	ctx: &egui::Context,
	work: impl FnOnce() -> T + Send + 'static,
) -> mpsc::Receiver<T> {
	let (tx, rx) = mpsc::channel();
	let ctx = ctx.clone();
	std::thread::spawn(move || {
		// The receiver is gone if the user left the screen that started the task.
		let _ = tx.send(work());
		ctx.request_repaint();
	});
	rx
}
