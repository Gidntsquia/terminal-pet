use super::*;

#[test]
fn breed_names_match_with_hyphens_spaces_or_underscores() {
    let cat: &dyn Pet = &crate::cat::CAT;
    let at = |n: &str| cat.breeds().iter().position(|b| *b == n).unwrap();
    for (given, name) in [
        ("maine-coon", "maine-coon"),
        ("Maine Coon", "maine-coon"),
        ("scottish-fold", "scottish-fold"),
        ("scottish_fold", "scottish-fold"),
    ] {
        assert_eq!(parse_breed(cat, given), Some(Ok(at(name))), "{given}");
    }
}
