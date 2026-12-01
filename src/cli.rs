use crate::capsule_calc::equivalence::{check_terms_equivalent, TermEquivalenceResult};
use crate::capsule_calc::garbage_collection::collect_garbage;
use crate::capsule_calc::interpreting::{is_irreducible, take_step_lazy};
use crate::capsule_calc::{displaying::display_capsule, interpreting::take_step};
use crate::capsule_calc::{Environment, Term};
use crate::compiler::compile;
use std::io::{self, Write};

const CORRECTNESS_TEST_STEP_LIMIT: usize = 5000;

pub fn start_cli() -> io::Result<()> {
    let stdin = io::stdin();
    loop {
        println!("Options:");
        println!(" 1. Do correctness tests.");
        println!(" 2. Start interactive stepper using the term in 'cli_input.txt'.");
        print!("Select an option (1, 2, or q to quit): ");
        io::stdout().flush()?;

        let mut choice = String::new();
        if stdin.read_line(&mut choice)? == 0 {
            return Ok(());
        }

        match choice.trim() {
            "1" => {
                return do_correctness_tests();
            }
            "2" => {
                let input = std::fs::read_to_string("cli_input.txt")?;
                let term = compile(&input);
                let environment = Environment::new();

                return start_interactive_stepper(term, environment);
            }
            "q" => {
                return Ok(());
            }
            _ => println!("Invalid option. Please enter 1, 2, or q.\n"),
        }
    }
}

pub fn do_correctness_tests() -> io::Result<()> {
    for entry in std::fs::read_dir("tests/starting_term")? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }

        let file_name = entry.file_name();
        println!("\nRunning test for '{}':", file_name.to_string_lossy());

        let starting_input = std::fs::read_to_string(entry.path())?;
        let reduced_path = std::path::Path::new("tests/reduced_term").join(&file_name);
        let reduced_input = match std::fs::read_to_string(reduced_path) {
            Ok(input) => input,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                println!("  \x1b[33mCould not find corresponding file.\x1b[0m");
                continue;
            }
            Err(error) => return Err(error),
        };

        let starting_term = compile(&starting_input);
        let reduced_term = compile(&reduced_input);
        run_correctness_test(
            starting_term.clone(),
            &reduced_term,
            take_step,
            "Call by value",
        );
        run_correctness_test(starting_term, &reduced_term, take_step_lazy, "Call by name");
    }

    Ok(())
}

fn run_correctness_test(
    mut term: Box<Term>,
    reduced_term: &Term,
    step: fn(&mut Box<Term>, &mut Environment),
    strategy: &str,
) {
    let mut environment = Environment::new();
    for _ in 0..CORRECTNESS_TEST_STEP_LIMIT {
        if is_irreducible(&term) {
            break;
        }
        step(&mut term, &mut environment);
    }

    if !is_irreducible(&term) {
        println!(
            "  \x1b[33mDid not fully reduce after {CORRECTNESS_TEST_STEP_LIMIT} steps.\x1b[0m"
        );
        return;
    }

    match check_terms_equivalent(term.as_ref(), reduced_term) {
        TermEquivalenceResult::Ok(true) => {
            println!("  {strategy} \x1b[32mSUCCEEDED\x1b[0m");
        }
        TermEquivalenceResult::Ok(false) => {
            println!("  {strategy} \x1b[31mFAILED\x1b[0m");
        }
        TermEquivalenceResult::EncounteredFreeVar => {
            println!("  \x1b[33mEncountered a free variable while checking equivalence\x1b[0m");
        }
        TermEquivalenceResult::Error => {
            println!("  \x1b[33mEncountered an error while checking equivalence\x1b[0m");
        }
    }
}

pub fn start_interactive_stepper(mut term: Box<Term>, mut environment: Environment) -> io::Result<()> {
    let stdin = io::stdin();
    let mut iteration = 1;
    let mut doing_lazy = false;

    loop {
        println!("{}", "-".repeat(80));
        println!("Iteration #{}", iteration);
        match is_irreducible(&term) {
            true => println!("\x1b[34m(NOT reducible)\x1b[0m"),
            false => println!("\x1b[35m(reducible)\x1b[0m"),
        }
        println!();
        println!("{}", display_capsule(&term, &environment));
        println!();
        print!("Enter command, or `h` for help: ");
        io::stdout().flush()?;

        let mut input = String::new();
        loop {
            input.clear();
            if stdin.read_line(&mut input)? == 0 {
                return Ok(());
            }

            match input.trim() {
                "h" => {
                    println!();
                    println!("Commands:");
                    println!("  Enter  Take a step and collect garbage");
                    println!("  s      Take a step without collecting garbage");
                    println!("  g      Collect garbage");
                    #[rustfmt::skip]
                    println!("  <n>    Take up to n steps, stopping if irreducible, and collect garbage");
                    #[rustfmt::skip]
                    println!("  <n>s   Take up to n steps, stopping if irreducible, without collecting garbage");
                    println!("  l      Toggle lazy evaluation");
                    println!("  h      Display this help message");
                    println!("  q      Quit");
                    println!();
                    print!("Enter command, or `h` for help: ");
                    io::stdout().flush()?;
                }
                "q" => return Ok(()),
                "" => {
                    take_step_lazy_or_not(&mut term, &mut environment, doing_lazy);
                    collect_garbage(&term, &mut environment);
                    iteration += 1;
                    break;
                }
                "s" => {
                    take_step_lazy_or_not(&mut term, &mut environment, doing_lazy);
                    iteration += 1;
                    break;
                }
                "g" => {
                    collect_garbage(&term, &mut environment);
                    break;
                }
                "l" => {
                    doing_lazy = !doing_lazy;
                    println!();
                    println!(
                        "Lazy evaluation is now {}",
                        match doing_lazy {
                            true => "ON",
                            false => "OFF",
                        }
                    );
                    println!();
                    print!("Enter command, or `h` for help: ");
                    io::stdout().flush()?;
                }
                command if command.ends_with('s') => {
                    let steps = command.strip_suffix('s').unwrap_or("");
                    match steps.parse::<usize>() {
                        Ok(steps) => {
                            for _ in 0..steps {
                                if is_irreducible(&term) {
                                    break;
                                }
                                take_step_lazy_or_not(&mut term, &mut environment, doing_lazy);
                                iteration += 1;
                            }
                            break;
                        }
                        _ => {
                            println!();
                            println!("Unknown command.");
                            println!();
                            print!("Enter command, or `h` for help: ");
                            io::stdout().flush()?;
                        }
                    }
                }
                command => match command.parse::<usize>() {
                    Ok(steps) => {
                        for _ in 0..steps {
                            if is_irreducible(&term) {
                                break;
                            }
                            take_step_lazy_or_not(&mut term, &mut environment, doing_lazy);
                            iteration += 1;
                        }
                        collect_garbage(&term, &mut environment);
                        break;
                    }
                    _ => {
                        println!();
                        println!("Unknown command.");
                        println!();
                        print!("Enter command, or `h` for help: ");
                        io::stdout().flush()?;
                    }
                },
            }
        }
    }
}

fn take_step_lazy_or_not(term: &mut Box<Term>, environment: &mut Environment, doing_lazy: bool) {
    if doing_lazy {
        take_step_lazy(term, environment);
    } else {
        take_step(term, environment);
    }
}
