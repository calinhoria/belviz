//! Ordered projectM playlist rules (Playlist/Filter.cpp, 569b46e).
//! Matching is case-sensitive and operates on bytes, including for '?'.
//! Unlike projectM, a `*` after `**/` can fall back to the `**`, so recursive
//! rules such as `-**/*.milk` work.
#[derive(Default, Clone)]
pub struct PlaylistFilter(pub Vec<String>);

impl PlaylistFilter {
    pub fn passes(&self, name: &str) -> bool {
        self.0
            .iter()
            .find(|rule| !rule.is_empty() && matches_rule(name, rule))
            .is_none_or(|rule| rule.starts_with('+'))
    }
}
fn sep(c: u8) -> bool {
    matches!(c, b'/' | b'\\')
}

fn matches_rule(name: &str, rule: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let mut path = name.as_bytes();
    let mut pat = rule.strip_prefix(['+', '-']).unwrap_or(rule).as_bytes();
    if pat.first().is_some_and(|&c| sep(c)) {
        while path.len() >= 2 && path[0] == b'.' && sep(path[1]) {
            path = &path[2..];
        }
        while path.first().is_some_and(|&c| sep(c)) {
            path = &path[1..];
        }
        pat = &pat[1..];
    } else if !pat.iter().copied().any(sep) {
        path = path.rsplit(|&c| sep(c)).next().unwrap();
    }
    let (mut i, mut j) = (0, 0);
    // Backtrack points as (path, pattern) positions. A `*` cannot cross a
    // separator, but `**/` can, so it stays available when a later `*` fails.
    let mut star = None;
    let mut glob = None;
    while i < path.len() {
        let c = path[i];
        match pat.get(j).copied() {
            Some(b'*') => {
                j += 1;
                if pat.get(j) == Some(&b'*') {
                    j += 1;
                    if j == pat.len() {
                        return true;
                    }
                    if !sep(pat[j]) {
                        return false;
                    }
                    j += 1;
                    glob = Some((i, j));
                    star = None;
                } else {
                    star = Some((i, j));
                }
                continue;
            }
            Some(v) if (v == b'?' && !sep(c)) || v == c || (sep(v) && sep(c)) => {
                i += 1;
                j += 1;
                continue;
            }
            _ => {}
        }
        star = star.filter(|&(pos, _)| !sep(path[pos]));
        let Some((pos, next)) = star.as_mut().or(glob.as_mut()) else {
            return false;
        };
        *pos += 1;
        (i, j) = (*pos, *next);
    }
    pat[j..].iter().all(|&b| b == b'*')
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_match_wins() {
        let f = PlaylistFilter(vec!["".into(), "+Star?.milk".into(), "-*.milk".into()]);
        assert!(f.passes(r"a\Star1.milk"));
        assert!(!f.passes("a/star1.milk"));
        assert!(!f.passes("a/Star12.milk"));
        assert!(f.passes("a/Star12.belviz"));
    }
    #[test]
    fn path_boundaries() {
        assert!(matches_rule(r"././a\b/c.milk", "/a/**/c.milk"));
        assert!(matches_rule("a/c.milk", "a/**/c.milk"));
        assert!(!matches_rule("a/b/c.milk", "a/*.milk"));
        assert!(!matches_rule("a/b/c.milk", "a?b/c.milk"));
        assert!(!matches_rule("a/b/c.milk", "a/**c.milk"));
        assert!(matches_rule("a/b/c.milk", "a/**"));
        assert!(matches_rule("a/b/c.milk", "*/b/*.milk"));
    }
    #[test]
    fn recursive_rules_with_a_later_star() {
        assert!(matches_rule("/x/y.milk", "-**/*.milk"));
        assert!(matches_rule("y.milk", "-**/*.milk"));
        assert!(matches_rule("a/b/y.milk", "a/**/*.milk"));
        assert!(matches_rule("a/b/c/d/y.milk", "a/**/c/*/*.milk"));
        assert!(!matches_rule("a/b/y.belviz", "a/**/*.milk"));
        assert!(!matches_rule("b/b/y.milk", "a/**/*.milk"));
        assert!(!matches_rule("a/b/c/y.milk", "a/**/b/*.milk"));
    }
}
