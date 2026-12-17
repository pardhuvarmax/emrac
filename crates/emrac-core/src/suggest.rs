//! "Did you mean": the nearest known words to a mistyped one. Pure functions; what to do with the
//! answer (ask, re-run) is the command line's business.

/// Edit distance counting an insertion, a deletion, a substitution and the swap of two neighbouring
/// letters (`isntall`) as one step each (the "optimal string alignment" form of Damerau–Levenshtein).
pub fn distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (n, m) = (a.len(), b.len());
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = best;
        }
    }
    d[n][m]
}

/// How many edits a word of this length may be away from a candidate and still be offered: strict for
/// short words (two letters off from a three-letter word is a different word).
pub fn allowed(len: usize) -> usize {
    match len {
        0..=2 => 0,
        3..=4 => 1,
        5..=8 => 2,
        _ => 3,
    }
}

/// The candidates nearest to `word`, best first, at most `limit`. A candidate that is the word itself
/// is never offered (a name that exists is not a typo), the comparison ignores case, and only the
/// candidates at the best distance are kept (a tie is a short list, not a ranking pretending to know).
pub fn closest<'a, I>(word: &str, candidates: I, limit: usize) -> Vec<String>
where
    I: IntoIterator<Item = &'a str>,
{
    let w = word.to_lowercase();
    let max = allowed(w.chars().count());
    let mut scored: Vec<(usize, String)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for c in candidates {
        if c == word || !seen.insert(c) {
            continue;
        }
        let lc = c.to_lowercase();
        // `ripgre` is nearer to `ripgrep` than its edit distance says: a prefix always counts as one step
        let prefix = w.chars().count() >= 3 && lc.starts_with(&w);
        let d = if prefix { 1 } else { distance(&w, &lc) };
        if d <= max.max(usize::from(prefix)) {
            scored.push((d, c.to_string()));
        }
    }
    scored.sort();
    let Some(best) = scored.first().map(|(d, _)| *d) else {
        return Vec::new();
    };
    scored
        .into_iter()
        .take_while(|(d, _)| *d == best)
        .map(|(_, c)| c)
        .take(limit)
        .collect()
}

/// The package names to offer from: the installed ones, or those in the sync databases. Empty when
/// libalpm cannot be opened (no suggestion is better than an error on top of an error).
pub fn package_names(installed: bool) -> Vec<String> {
    match crate::backend::AlpmBackend::init() {
        Ok(b) if installed => b.installed_names(),
        Ok(b) => b.sync_names(),
        Err(_) => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swap_is_one_step_and_the_rest_is_ordinary() {
        assert_eq!(distance("isntall", "install"), 1);
        assert_eq!(distance("instll", "install"), 1);
        assert_eq!(distance("installl", "install"), 1);
        assert_eq!(distance("intsall", "install"), 1);
        assert_eq!(distance("kitten", "sitting"), 3);
        assert_eq!(distance("", "abc"), 3);
        assert_eq!(distance("same", "same"), 0);
    }

    #[test]
    fn near_words_are_offered_and_far_ones_are_not() {
        let cmds = [
            "install",
            "remove",
            "reinstall",
            "upgrade",
            "search",
            "info",
        ];
        assert_eq!(closest("instll", cmds, 3), vec!["install"]);
        assert_eq!(closest("isntall", cmds, 3), vec!["install"]);
        assert_eq!(closest("serach", cmds, 3), vec!["search"]);
        assert_eq!(closest("upgarde", cmds, 3), vec!["upgrade"]);
        assert!(closest("banana", cmds, 3).is_empty());
        // short words: two letters off is a different word
        assert!(closest("ls", ["rm", "ln", "lsblk"], 3).is_empty());
        assert!(closest("inf", ["info", "ifconfig"], 3) == vec!["info"]);
    }

    #[test]
    fn only_the_best_distance_is_kept_and_the_word_itself_never() {
        let names = ["ripgrep", "ripgrep-all", "rip", "ripper"];
        assert_eq!(closest("ripgrpe", names, 3), vec!["ripgrep"]);
        // an exact match is not a typo
        assert!(closest("ripgrep", ["ripgrep"], 3).is_empty());
        // a tie gives a short list, in a fixed order
        assert_eq!(
            closest("fooa", ["foob", "fooc", "xxxx"], 3),
            vec!["foob", "fooc"]
        );
        assert_eq!(closest("fooa", ["foob", "fooc"], 1), vec!["foob"]);
    }

    #[test]
    fn case_is_ignored_and_a_prefix_counts() {
        assert_eq!(closest("RipGrep", ["ripgrep"], 3), vec!["ripgrep"]);
        assert_eq!(closest("ripgre", ["ripgrep", "other"], 3), vec!["ripgrep"]);
        assert_eq!(closest("fire", ["firefox"], 3), vec!["firefox"]);
        // too short to be a prefix of anything meaningful
        assert!(closest("fi", ["firefox"], 3).is_empty());
    }
}
