fn main() -> eframe::Result<()> {
    if std::env::args_os().len() == 1 {
        return localcas::app::run();
    }
    let code = localcas::cli::run_from_env();
    if code == 0 {
        Ok(())
    } else {
        std::process::exit(code);
    }
}
