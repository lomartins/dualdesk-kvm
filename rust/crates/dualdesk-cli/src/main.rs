fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (code, out) = dualdesk_cli::cli::run(&args, &mut std::io::stdin());
    println!("{out}");
    std::process::exit(code);
}
