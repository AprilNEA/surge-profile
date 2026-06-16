//! The `#!REQUIREMENT` expression language.

use surge_profile::requirement::{Env, Requirement, RequirementError};
use surge_profile::Platform;

fn eval(expr: &str, env: &Env) -> bool {
    Requirement::parse(expr).unwrap().evaluate(env)
}

#[test]
fn equality_on_strings() {
    let env = Env::new().system("iOS");
    assert!(eval("SYSTEM == 'iOS'", &env));
    assert!(eval("SYSTEM = 'iOS'", &env));
    assert!(!eval("SYSTEM == 'macOS'", &env));
    assert!(eval("SYSTEM != 'macOS'", &env));
    assert!(eval("SYSTEM <> 'macOS'", &env));
}

#[test]
fn version_comparison() {
    let env = Env::new().core_version("1500").system_version("14.2");
    assert!(eval("CORE_VERSION >= 1500", &env));
    assert!(eval("CORE_VERSION => 1500", &env)); // alias
    assert!(!eval("CORE_VERSION > 1500", &env));
    assert!(eval("SYSTEM_VERSION >= 14.0", &env));
    assert!(eval("SYSTEM_VERSION <= 14.10", &env));
    assert!(eval("SYSTEM_VERSION =< 15", &env)); // alias
    assert!(!eval("SYSTEM_VERSION < 14.0", &env));
}

#[test]
fn boolean_operators_and_precedence() {
    let env = Env::new().system("iOS").core_version("1600");
    assert!(eval("SYSTEM == 'iOS' AND CORE_VERSION >= 1500", &env));
    assert!(eval("SYSTEM == 'iOS' && CORE_VERSION >= 1500", &env));
    assert!(eval("SYSTEM == 'tvOS' OR CORE_VERSION >= 1500", &env));
    assert!(eval("SYSTEM == 'tvOS' || CORE_VERSION >= 1500", &env));
    assert!(eval("NOT SYSTEM == 'macOS'", &env));
    assert!(eval("!(SYSTEM == 'macOS')", &env));
    // OR binds looser than AND: false AND true, OR true => true
    assert!(eval(
        "SYSTEM == 'macOS' AND CORE_VERSION >= 1500 OR SYSTEM == 'iOS'",
        &env
    ));
}

#[test]
fn parentheses_group() {
    let env = Env::new().system("iOS").core_version("1000");
    // Without parens AND binds tighter; parens force the OR first.
    assert!(!eval(
        "(SYSTEM == 'iOS' OR SYSTEM == 'macOS') AND CORE_VERSION >= 1500",
        &env
    ));
    assert!(eval(
        "(SYSTEM == 'iOS' OR SYSTEM == 'macOS') AND CORE_VERSION >= 500",
        &env
    ));
}

#[test]
fn string_operators() {
    let env = Env::new().device_model("iPhone15,2").language("en-US");
    assert!(eval("DEVICE_MODEL BEGINSWITH 'iPhone'", &env));
    assert!(eval("DEVICE_MODEL CONTAINS 'Phone'", &env));
    assert!(eval("DEVICE_MODEL ENDSWITH '15,2'", &env));
    assert!(eval("LANGUAGE LIKE 'en-*'", &env));
    assert!(eval("DEVICE_MODEL MATCHES 'iPhone??,?'", &env));
    assert!(!eval("DEVICE_MODEL BEGINSWITH 'iPad'", &env));
}

#[test]
fn missing_variable_is_treated_as_literal() {
    let env = Env::new();
    // Unset SYSTEM resolves to the literal "SYSTEM".
    assert!(eval("SYSTEM == SYSTEM", &env));
}

#[test]
fn errors() {
    assert_eq!(Requirement::parse(""), Err(RequirementError::Empty));
    assert!(matches!(
        Requirement::parse("SYSTEM =="),
        Err(RequirementError::UnexpectedEnd)
    ));
    assert!(matches!(
        Requirement::parse("SYSTEM == 'unterminated"),
        Err(RequirementError::UnterminatedString { .. })
    ));
    assert!(matches!(
        Requirement::parse("SYSTEM == 'iOS' EXTRA"),
        Err(RequirementError::Trailing { .. })
    ));
}

#[test]
fn parse_via_fromstr_and_tryfrom() {
    let _: Requirement = "SYSTEM == 'iOS'".parse().unwrap();
    let _ = Requirement::try_from("SYSTEM == 'iOS'").unwrap();
}

#[test]
fn raw_text_preserved() {
    let req = Requirement::parse("CORE_VERSION >= 1500").unwrap();
    assert_eq!(req.as_str(), "CORE_VERSION >= 1500");
    assert_eq!(req.to_string(), "CORE_VERSION >= 1500");
}

#[test]
fn platform_expands_to_requirement() {
    let req: Requirement = Platform::Ios.into();
    let env = Env::new().system("iOS");
    assert!(req.evaluate(&env));
    assert_eq!(req.as_str(), "SYSTEM == 'iOS'");
}
