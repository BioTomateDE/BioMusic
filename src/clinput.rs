use rustyline::error::ReadlineError;

fn editor() -> rustyline::DefaultEditor {
    rustyline::DefaultEditor::new().expect("failed to initialize stdin editor")
}

fn handle_read_result(result: rustyline::Result<String>) -> String {
    match result {
        Ok(string) => string.trim().to_owned(),
        Err(ReadlineError::Eof) => {
            println!("Got EOF; aborted program.");
            std::process::exit(2);
        }
        Err(ReadlineError::Interrupted) => {
            std::process::exit(130);
        }
        Err(e) => panic!("Failed to read line from stdin: {e}"),
    }
}

pub fn clinput<T>(prompt: &'static str, f: impl Fn(String) -> anyhow::Result<T>) -> T {
    let mut rl = editor();
    let prompt = &format!("\x1B[1m{prompt}:\x1B[0m ");
    loop {
        let input: String = handle_read_result(rl.readline(prompt));
        if input.is_empty() {
            continue;
        }
        let _: Result<_, _> = rl.add_history_entry(input.as_str());
        match f(input) {
            Ok(x) => return x,
            Err(e) => crate::print_error(&e),
        }
    }
}

pub fn clinput_default<T>(prompt: &'static str, default: &str, f: impl Fn(String) -> anyhow::Result<T>) -> T {
    let mut rl = editor();
    let _: Result<_, _> = rl.add_history_entry(default);
    let prompt = &format!("\x1B[1m{prompt}:\x1B[0m ");

    let input: String = handle_read_result(rl.readline_with_initial(prompt, (default, "")));
    if !input.is_empty() {
        let _: Result<_, _> = rl.add_history_entry(input.as_str());
        match f(input) {
            Ok(x) => return x,
            Err(e) => crate::print_error(&e),
        }
    }

    loop {
        let input: String = handle_read_result(rl.readline(prompt));
        if input.is_empty() {
            continue;
        }
        let _: Result<_, _> = rl.add_history_entry(input.as_str());
        match f(input) {
            Ok(x) => return x,
            Err(e) => crate::print_error(&e),
        }
    }
}

pub fn clinput_bool(prompt: &'static str, default: bool) -> bool {
    const DEFAULT_YES: &str = "[Y/n]";
    const DEFAULT_NO: &str = "[y/N]";

    let yesno = if default { DEFAULT_YES } else { DEFAULT_NO };
    let prompt = &format!("{prompt} {yesno} ");
    let mut rl = editor();

    loop {
        let input: String = handle_read_result(rl.readline(prompt));
        match input.as_str() {
            "" => return default,
            "Y" | "y" => return true,
            "N" | "n" => return false,
            _ => {}
        }
    }
}
