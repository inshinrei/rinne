pub fn name() -> &'static str {
    "rinne"
}

#[cfg(test)]
mod tests {
    use super::name;

    #[test]
    fn name_is_rinne() {
        assert_eq!(name(), "rinne");
    }
}
