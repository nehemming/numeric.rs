//! Generates the protocol buffer messages from the schemas of the crate,
//! for `tests/schema.rs` to compare with the crate's hand-written ones.
//! Needs `protoc` on the path.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let proto = "../proto";
    println!("cargo::rerun-if-changed={proto}");
    prost_build::compile_protos(
        &[
            format!("{proto}/numeric/v1/numeric.proto"),
            format!("{proto}/google/type/decimal.proto"),
        ],
        &[proto],
    )?;
    Ok(())
}
