use robius_file_example::PickerApp;

fn main() -> eframe::Result {
    eframe::run_native(
        "File Picker",
        Default::default(),
        Box::new(|_cc| Ok(Box::new(PickerApp::new()))),
    )
}
