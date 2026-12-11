fn main() {
    let code = downloadfast_app::run().unwrap_or_else(|e| {
        downloadfast_app::report_fatal(&format!("{e:#}"), false);
        1
    });
    std::process::exit(code);
}
