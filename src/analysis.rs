use std::collections::HashSet;

use crate::capsule_calc::{Environment, Term, Var, interpreting::is_irreducible};

/// Checks whether lazy evaluation can defer work without changing the term's behavior.
///
/// The check is conservative around assignments and expressions that may be unused.
pub fn can_do_lazy(term: &Term, environment: &Environment) -> bool {
    let mut assigned_variables = HashSet::new();
    collect_assigned_variables(term, &mut assigned_variables);

    can_do_lazy_inner(term, environment, &assigned_variables, &mut HashSet::new())
}

fn can_do_lazy_inner(
    term: &Term,
    environment: &Environment,
    assigned_variables: &HashSet<Var>,
    resolving_variables: &mut HashSet<Var>,
) -> bool {
    match term {
        Term::Const(_)
        | Term::ConstFuncUnary(_)
        | Term::ConstFuncBinary(_)
        | Term::Lambda(_, _) => true,
        Term::Var(variable) => {
            let Some(value) = environment.lookup(variable) else {
                return true;
            };

            if is_irreducible(value) {
                return true;
            }

            if !resolving_variables.insert(variable.clone()) {
                return false;
            }

            let mut dependencies = HashSet::new();
            let safe =
                collect_dependencies(value, environment, resolving_variables, &mut dependencies)
                    && !contains_effects(value, environment, &mut HashSet::new())
                    && dependencies.is_disjoint(assigned_variables);
            resolving_variables.remove(variable);
            safe
        }
        Term::Application(function, argument) => {
            let function = required(function);
            let argument = required(argument);

            if !is_irreducible(function) {
                return can_do_lazy_inner(
                    function,
                    environment,
                    assigned_variables,
                    resolving_variables,
                );
            }

            if let Term::Lambda(parameter, body) = function {
                if is_irreducible(argument) {
                    return true;
                }

                let body = required(body);
                minimum_uses(body, parameter) > 0
                    && !contains_effects(argument, environment, &mut HashSet::new())
                    && !contains_effects(body, environment, &mut HashSet::new())
            } else if !is_irreducible(argument) {
                can_do_lazy_inner(
                    argument,
                    environment,
                    assigned_variables,
                    resolving_variables,
                )
            } else {
                true
            }
        }
        Term::Assignment(_, value) => is_irreducible(required(value)),
        Term::IfThenElse(condition, _, _) => {
            let condition = required(condition);
            is_irreducible(condition)
                || can_do_lazy_inner(
                    condition,
                    environment,
                    assigned_variables,
                    resolving_variables,
                )
        }
    }
}

fn required(term: &Option<Box<Term>>) -> &Term {
    term.as_deref()
        .expect("A term child should never be missing during analysis.")
}

fn collect_assigned_variables(term: &Term, assigned: &mut HashSet<Var>) {
    match term {
        Term::Assignment(variable, value) => {
            assigned.insert(variable.clone());
            collect_assigned_variables(required(value), assigned);
        }
        Term::Lambda(_, body) => collect_assigned_variables(required(body), assigned),
        Term::Application(function, argument) => {
            collect_assigned_variables(required(function), assigned);
            collect_assigned_variables(required(argument), assigned);
        }
        Term::IfThenElse(condition, then_case, else_case) => {
            collect_assigned_variables(required(condition), assigned);
            collect_assigned_variables(required(then_case), assigned);
            collect_assigned_variables(required(else_case), assigned);
        }
        Term::Const(_) | Term::ConstFuncUnary(_) | Term::ConstFuncBinary(_) | Term::Var(_) => {}
    }
}

fn minimum_uses(term: &Term, variable: &Var) -> usize {
    match term {
        Term::Var(found) => usize::from(found == variable),
        Term::Lambda(_, _) => 0,
        Term::Assignment(_, body) => minimum_uses(required(body), variable),
        Term::Application(function, argument) => minimum_uses(required(function), variable)
            .saturating_add(minimum_uses(required(argument), variable)),
        Term::IfThenElse(condition, then_case, else_case) => {
            minimum_uses(required(condition), variable).saturating_add(
                minimum_uses(required(then_case), variable)
                    .min(minimum_uses(required(else_case), variable)),
            )
        }
        Term::Const(_) | Term::ConstFuncUnary(_) | Term::ConstFuncBinary(_) => 0,
    }
}

fn contains_effects(
    term: &Term,
    environment: &Environment,
    resolving_variables: &mut HashSet<Var>,
) -> bool {
    match term {
        Term::Assignment(_, _) => true,
        Term::Var(variable) => {
            let Some(value) = environment.lookup(variable) else {
                return false;
            };

            if !resolving_variables.insert(variable.clone()) {
                return true;
            }
            let has_effects = contains_effects(value, environment, resolving_variables);
            resolving_variables.remove(variable);
            has_effects
        }
        Term::Lambda(_, body) => contains_effects(required(body), environment, resolving_variables),
        Term::Application(function, argument) => {
            contains_effects(required(function), environment, resolving_variables)
                || contains_effects(required(argument), environment, resolving_variables)
        }
        Term::IfThenElse(condition, then_case, else_case) => {
            contains_effects(required(condition), environment, resolving_variables)
                || contains_effects(required(then_case), environment, resolving_variables)
                || contains_effects(required(else_case), environment, resolving_variables)
        }
        Term::Const(_) | Term::ConstFuncUnary(_) | Term::ConstFuncBinary(_) => false,
    }
}

fn collect_dependencies(
    term: &Term,
    environment: &Environment,
    resolving_variables: &mut HashSet<Var>,
    dependencies: &mut HashSet<Var>,
) -> bool {
    match term {
        Term::Var(variable) => {
            dependencies.insert(variable.clone());
            let Some(value) = environment.lookup(variable) else {
                return true;
            };

            if !resolving_variables.insert(variable.clone()) {
                return false;
            }
            let safe = collect_dependencies(value, environment, resolving_variables, dependencies);
            resolving_variables.remove(variable);
            safe
        }
        Term::Lambda(_, body) | Term::Assignment(_, body) => collect_dependencies(
            required(body),
            environment,
            resolving_variables,
            dependencies,
        ),
        Term::Application(function, argument) => {
            collect_dependencies(
                required(function),
                environment,
                resolving_variables,
                dependencies,
            ) && collect_dependencies(
                required(argument),
                environment,
                resolving_variables,
                dependencies,
            )
        }
        Term::IfThenElse(condition, then_case, else_case) => {
            collect_dependencies(
                required(condition),
                environment,
                resolving_variables,
                dependencies,
            ) && collect_dependencies(
                required(then_case),
                environment,
                resolving_variables,
                dependencies,
            ) && collect_dependencies(
                required(else_case),
                environment,
                resolving_variables,
                dependencies,
            )
        }
        Term::Const(_) | Term::ConstFuncUnary(_) | Term::ConstFuncBinary(_) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::can_do_lazy;
    use crate::{
        capsule_calc::{Environment, t_var, v_new},
        compiler::compile,
    };

    #[test]
    fn allows_pure_delayed_argument_that_is_used() {
        assert!(can_do_lazy(
            &compile(r"(\x -> x) (1 + 2)"),
            &Environment::new()
        ));
    }

    #[test]
    fn rejects_pure_delayed_argument_that_is_unused() {
        assert!(!can_do_lazy(
            &compile(r"(\x -> unit) (1 + 2)"),
            &Environment::new()
        ));
        assert!(!can_do_lazy(
            &compile(r"(\x -> \y -> x) (1 + 2)"),
            &Environment::new()
        ));
    }

    #[test]
    fn rejects_delaying_effectful_arguments_and_assignments() {
        assert!(!can_do_lazy(
            &compile(r"(\x -> x) (a := 1)"),
            &Environment::new()
        ));
        assert!(!can_do_lazy(&compile("a := 1 + 2"), &Environment::new()));
    }

    #[test]
    fn rejects_delaying_an_effectful_environment_definition() {
        let binding = v_new("alias");
        let environment =
            Environment::new().with(binding.clone(), compile("source := 1").as_ref().clone());
        assert!(!can_do_lazy(&t_var(binding), &environment));
    }

    #[test]
    fn rejects_a_delayed_definition_whose_dependency_is_reassigned() {
        let source = v_new("source");
        let function = v_new("function");
        let environment = Environment::new()
            .with(source, compile("1").as_ref().clone())
            .with(function.clone(), compile("source + 2").as_ref().clone());

        assert!(!can_do_lazy(
            &compile("function (source := 3)"),
            &environment
        ));
    }
}
