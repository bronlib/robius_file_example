use eframe::egui;
use robius_file_picker::{FileDialog, LocalFile};
use std::{
    io::Read,
    path::{Path, PathBuf},
    sync::mpsc::{channel, Receiver, Sender},
};


#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {

    // while robius-file-picker needs the NativeActivity to launch its fragment.
    unsafe { robius_android_env::set_activity_ptr(app.activity_as_ptr()) };
    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };
    if let Err(err) = eframe::run_native(
			"Robius File Picker App",
			options,
			Box::new(|_cc| Ok(Box::new(PickerApp::new()))),
)    {
          eprintln!("Failed to start app: {err}");
     }

}


enum Msg {
    Picked(LocalFile),
    Cancelled,
    Failed(String),
}

/// Opens the system file picker. The callback runs on a background thread, so
/// the (possibly large) copy of a content:// URI into the app cache happens
/// there too and never blocks the UI.
fn open_picker(tx: Sender<Msg>, ctx: egui::Context) -> Result<(), String> {
    FileDialog::new()
    .set_title("Open file")
    .pick_file(move |result| {
        let msg = match result {
            Ok(Some(picked)) => match picked.into_local_file() {
                Ok(local) => Msg::Picked(local),
                Err(e) => Msg::Failed(format!("{e:?}")),
            },
            Ok(None) => Msg::Cancelled,
            Err(e) => Msg::Failed(format!("{e:?}")),
        };
        let _ = tx.send(msg);
        ctx.request_repaint();
    })
    .map_err(|e| format!("{e:?}"))
}

/// >>> Your own code goes here: it just gets a normal filesystem path. <<<
fn work_with(path: &Path) -> std::io::Result<String> {
    let size = std::fs::metadata(path)?.len();
    let mut head = Vec::new();
    std::fs::File::open(path)?.take(1024).read_to_end(&mut head)?;
    Ok(format!(
        "{size} bytes, first bytes: {:02x?}",
        &head[..head.len().min(32)]
    ))
}

pub struct PickerApp {
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    busy: bool,
    status: String,
    /// Keep this alive as long as you use the path: on Android the path points
    /// to a temp copy that is deleted when the last LocalFile clone is dropped.
    file: Option<LocalFile>,
    result: String,
}

impl PickerApp {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self {
            tx,
            rx,
            busy: false,
            status: "No file selected".into(),
            file: None,
            result: String::new(),
        }
    }

    /// The picked file as an owned PathBuf, for use anywhere in your code.
    pub fn picked_path(&self) -> Option<PathBuf> {
        self.file.as_ref().map(|f| f.path().to_path_buf())
    }
}

impl eframe::App for PickerApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        while let Ok(msg) = self.rx.try_recv() {
            self.busy = false;
            match msg {
                Msg::Picked(local) => {
                    self.file = Some(local);
                    self.status = "File ready".into();
                    if let Some(path) = self.picked_path() {
                        self.result = work_with(&path).unwrap_or_else(|e| format!("Error: {e}"));
                    }
                }
                Msg::Cancelled => self.status = "Cancelled".into(),
                Msg::Failed(e) => self.status = format!("Error: {e}"),
            }
        }

        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(24.0); // clear the status bar
            ui.heading("File picker");
            if ui.add_enabled(!self.busy, egui::Button::new("Open file…")).clicked() {
                self.busy = true;
                if let Err(e) = open_picker(self.tx.clone(), ui.clone()) {
                    self.busy = false;
                    self.status = format!("Error: {e}");
                }
            }
            ui.label(&self.status);
            if let Some(path) = self.picked_path() {
                ui.separator();
                ui.label(path.display().to_string());
                ui.label(&self.result);
            }
        });
    }
}
