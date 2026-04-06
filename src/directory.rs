use std::{io::Result, path::PathBuf};

pub fn pipeline_dir() -> Result<PathBuf> {
    let mut dir = std::env::current_dir()?;

    dir.push("pipeline-rs");

    Ok(dir)
}