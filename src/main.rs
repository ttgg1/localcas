fn main() -> eframe::Result<()> {
    if let Some(arg) = std::env::args().nth(1) {
        if arg == "--version" || arg == "-V" {
            println!("localcas {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
    }
    localcas::app::run()
}
