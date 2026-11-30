use super::{builtin, param};
use crate::codegen::{FunctionRegistry, compile_primitive_expr, infer};
use crate::{
    ast::{Call, Expr, FunctionDef, Type},
    env::{Binding, CodegenState, EnumRegistry, Env, Storage},
    sourcemap::OutputBuffer,
    traits::TraitImplRegistry,
    types::{HeapVec as Vec, OutputString},
};
use anyhow::{Result, bail, ensure};
pub(super) fn definitions() -> Vec<FunctionDef> {
    vec![
        builtin(
            "std::test::assert",
            vec![param("condition", Type::Bool)],
            Some(Type::Unit),
        ),
        builtin(
            "std::test::assert_eq",
            vec![
                param("actual", Type::String),
                param("expected", Type::String),
            ],
            Some(Type::Unit),
        ),
    ]
}
pub(crate) fn check_eq(
    call: &Call,
    env: &Env,
    functions: &FunctionRegistry,
    impls: &TraitImplRegistry,
    enums: &EnumRegistry,
) -> Result<()> {
    let args = crate::codegen::call_support::resolve_call_args(call, &functions[&call.name])?;
    let ty = infer(args[0], env, functions, impls, enums)?;
    ensure!(
        ty == infer(args[1], env, functions, impls, enums)?,
        "assert_eq arguments must have the same type"
    );
    ensure!(
        !matches!(ty, Type::Task(_)),
        "assert_eq cannot compare task handles"
    );
    Ok(())
}
/// Compare structured values by their wire encoding, captured before the call
/// so a failed encoding stops the script instead of comparing two empty words.
pub(crate) fn encode_arg(
    binding: Binding,
    env: &mut Env,
    state: &mut CodegenState,
    inside_function: bool,
    out: &mut OutputBuffer,
) -> Result<Expr> {
    let (Storage::Aggregate(prefix) | Storage::Adt(prefix)) = &binding.storage else {
        bail!("assert_eq expected a structured value");
    };
    let temp = crate::codegen::wire::capture(&binding.ty, prefix, state, inside_function, out);
    env.insert(
        temp.clone(),
        Binding {
            ty: Type::String,
            storage: Storage::Primitive(temp.clone()),
        },
    );
    Ok(Expr::Var(temp))
}
pub(crate) fn render_eq(
    call: &Call,
    env: &Env,
    functions: &FunctionRegistry,
    impls: &TraitImplRegistry,
    enums: &EnumRegistry,
) -> Result<OutputString> {
    check_eq(call, env, functions, impls, enums)?;
    let args = crate::codegen::call_support::resolve_call_args(call, &functions[&call.name])?;
    let words = args
        .iter()
        .map(|arg| {
            ensure!(
                !infer(arg, env, functions, impls, enums)?.is_structured(),
                "assert_eq cannot compare structured values here"
            );
            compile_primitive_expr(arg, env, functions, impls, enums)
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(format!("ush_fn_std__test__assert_eq {}", words.join(" ")))
}
