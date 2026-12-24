use std::path::PathBuf;

pub fn samples() -> PathBuf {
    std::env::var_os("PSEUDONEXT_SAMPLES")
        .map(PathBuf::from)
        .expect("Set PSEUDONEXT_SAMPLES to your local compatibility fixtures directory")
}
