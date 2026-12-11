fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Wayle polls this on a timer: skip the generic dispatcher and its setup.
    if args.first().map(String::as_str) == Some("wayle") {
        std::process::exit(dualdesk_cli::wayle::main(&args[1..]));
    }
    let (code, out) = dualdesk_cli::cli::run(&args, &mut std::io::stdin());
    println!("{out}");
    std::process::exit(code);
}
