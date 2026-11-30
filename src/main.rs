use capsule_calc_interpreter::cli::start_cli;

fn main() -> std::io::Result<()> {
    start_cli()
}

// TODO: maybe use pairs instead of having a special step thing for constant functions with two args.
// TODO: make fresh vars more readable (maybe have a counter instead of adding a `'`)
// TODO: make a warning for if a user-defined variable is not [_a-zA-Z0-9]
// TODO: test lazy eval with a cycle
