use capsule_calc_interpreter::{
    capsule_calc::Environment, cli::start_interactive_stepper, compiler::compile,
};

fn main() -> std::io::Result<()> {
    let input = std::fs::read_to_string("cli_input.txt")?;
    let term = compile(&input);
    let environment = Environment::new();

    return start_interactive_stepper(term, environment);
}

// TODO: maybe use pairs instead of having a special step thing for constant functions with two args.
// TODO: make fresh vars more readable (maybe have a counter instead of adding a `'`)
// TODO: make a warning for if a user-defined variable is not [_a-zA-Z0-9]
// TODO: make the compiler not panic, but return a recoverable error
// TODO: in cli, reverse the function of 's' vs Enter. Also make 'l' do a step instead of toggling a thing.
