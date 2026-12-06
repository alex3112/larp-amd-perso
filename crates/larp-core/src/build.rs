//! Personal fork identity shared by the CLI, runtime log and GPU window.
//! Increment this single declaration once per pushed personal build.
//! This number identifies the executable, not the Xbox title or the
//! workspace package version. It is not part of any shader/cache key.

macro_rules! personal_build {
    ($number:literal) => {
        pub const NUMBER: u32 = $number;
        pub const CLI_VERSION: &str = concat!(env!("CARGO_PKG_VERSION"), " (personal build ", stringify!($number), ")");
    };
}

personal_build!(11);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cli_identifies_the_same_build() {
        assert!(CLI_VERSION.ends_with(&format!("(personal build {NUMBER})")));
    }
}
