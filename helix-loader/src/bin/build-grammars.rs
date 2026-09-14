fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("all");
    match cmd {
        "fetch" => helix_loader::grammar::fetch_grammars(false).expect("fetch failed"),
        "build" => helix_loader::grammar::build_grammars(None, false).expect("build failed"),
        _ => {
            helix_loader::grammar::fetch_grammars(false).expect("fetch failed");
            helix_loader::grammar::build_grammars(None, false).expect("build failed");
        }
    }
}
