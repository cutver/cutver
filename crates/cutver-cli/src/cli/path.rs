pub use crate::contract::relativize_path;

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn test_relativize_path_nested() {
        let root = Path::new("/workspace/project");
        assert_eq!(
            relativize_path("/workspace/project/crates/app/Cargo.toml", Some(root)),
            "crates/app/Cargo.toml"
        );
    }

    #[test]
    fn test_relativize_path_root() {
        let root = Path::new("/workspace/project");
        assert_eq!(
            relativize_path("/workspace/project/Cargo.toml", Some(root)),
            "Cargo.toml"
        );
    }

    #[test]
    fn test_relativize_path_outside() {
        let root = Path::new("/workspace/project");
        assert_eq!(
            relativize_path("/other/location/Cargo.toml", Some(root)),
            "/other/location/Cargo.toml"
        );
        assert_eq!(relativize_path("Cargo.toml", None), "Cargo.toml");
    }

    #[test]
    fn test_relativize_path_backslash_normalization() {
        let root = Path::new("C:\\repo");
        assert_eq!(
            relativize_path("C:\\repo\\src\\Cargo.toml", Some(root)),
            "src/Cargo.toml"
        );
        let root_forward = Path::new("C:/repo");
        assert_eq!(
            relativize_path("C:\\repo\\src\\Cargo.toml", Some(root_forward)),
            "src/Cargo.toml"
        );
    }
}
