use std::{env, error::Error, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let out_dir = PathBuf::from(env::var("OUT_DIR")?);
    let protoc = protoc_bin_vendored::protoc_bin_path()?;
    let mut config = tonic_prost_build::Config::new();
    config.protoc_executable(protoc);
    config.file_descriptor_set_path(out_dir.join("greeting_descriptor.bin"));

    tonic_prost_build::configure().compile_with_config(
        config,
        &["proto/greeting/v1/greeting.proto"],
        &["proto"],
    )?;

    println!("cargo:rerun-if-changed=proto/greeting/v1/greeting.proto");
    Ok(())
}
