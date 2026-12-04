mod bench;
mod container;
mod fat;
mod formula_cache;
mod img;
mod ingest;
mod latex;
mod library;
mod page;
mod pack;
mod post;
mod read;
mod serve;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = if args.first().map(String::as_str) == Some("read") {
        read::cli(&args[1..], &mut std::io::stdout(), &mut std::io::stderr())
    } else if args.first().map(String::as_str) == Some("serve") {
        serve::cli(&args[1..], &mut std::io::stdout(), &mut std::io::stderr())
    } else if args.first().map(String::as_str) == Some("answer") {
        post::cli(&args[1..], &mut std::io::stdout(), &mut std::io::stderr())
    } else {
        bench::cli(&args, &mut std::io::stdout(), &mut std::io::stderr())
    };
    std::process::exit(code);
}
