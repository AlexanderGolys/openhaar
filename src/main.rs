use std::env;
use std::process;

fn main() {
    let args: Vec<String> = env::args().collect();
    let command = match openhaar::parse_command(&args) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("{message}");
            process::exit(2);
        }
    };

    let result = match command {
        openhaar::Command::Analyze { path } => {
            openhaar::analyze_path(path).map(|metrics| openhaar::render_analysis(&metrics))
        }
        openhaar::Command::Compare { path, golden } => {
            openhaar::compare_paths(path, golden).map(|report| openhaar::render_comparison(&report))
        }
    };

    match result {
        Ok(output) => println!("{output}"),
        Err(error) => {
            eprintln!("openhaar failed: {error}");
            process::exit(1);
        }
    }
}
