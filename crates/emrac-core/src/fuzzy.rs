//! Fuzzy matching in the manner of `fzf`: each term's letters must appear in order, not next to each
//! other; a match that starts a word, runs on, or sits on a capital scores higher. Pure functions.

/// A match of one candidate: its score (higher is better) and where, in characters, its letters were
/// found in the *name* (empty when only the description matched).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub score: i64,
    pub positions: Vec<usize>,
}

const SCORE_MATCH: i64 = 16;
const BONUS_BOUNDARY: i64 = 8;
const BONUS_CAMEL: i64 = 6;
const BONUS_CONSECUTIVE: i64 = 5;
const BONUS_FIRST: i64 = 10;
const PENALTY_GAP_START: i64 = 3;
const PENALTY_GAP_EXTENSION: i64 = 1;

fn is_separator(c: char) -> bool {
    matches!(c, '-' | '_' | '/' | '.' | ' ' | ':' | '+' | '@')
}

/// Smart case: a term with a capital letter is matched exactly as typed; otherwise case is ignored.
fn case_sensitive(term: &str) -> bool {
    term.chars().any(char::is_uppercase)
}

/// One term against one text: the best score found and the character positions used.
fn match_term(term: &str, text: &str) -> Option<Match> {
    let sensitive = case_sensitive(term);
    let t: Vec<char> = term.chars().collect();
    if t.is_empty() {
        return Some(Match {
            score: 0,
            positions: Vec::new(),
        });
    }
    let chars: Vec<char> = text.chars().collect();
    let fold = |c: char| {
        if sensitive {
            c
        } else {
            c.to_lowercase().next().unwrap_or(c)
        }
    };
    let hay: Vec<char> = chars.iter().map(|&c| fold(c)).collect();
    let needle: Vec<char> = t.iter().map(|&c| fold(c)).collect();

    // forward: the earliest end of any in-order match
    let mut ti = 0;
    let mut end = None;
    for (i, &c) in hay.iter().enumerate() {
        if c == needle[ti] {
            ti += 1;
            if ti == needle.len() {
                end = Some(i);
                break;
            }
        }
    }
    let end = end?;
    // backward from that end: the tightest start for it
    let mut positions = vec![0usize; needle.len()];
    let mut ti = needle.len();
    let mut i = end + 1;
    while ti > 0 {
        i -= 1;
        if hay[i] == needle[ti - 1] {
            ti -= 1;
            positions[ti] = i;
        }
    }
    // score the span
    let mut score = 0i64;
    let mut prev: Option<usize> = None;
    for &p in &positions {
        score += SCORE_MATCH;
        let before = if p == 0 { None } else { Some(chars[p - 1]) };
        match before {
            None => score += BONUS_FIRST,
            Some(b) if is_separator(b) => score += BONUS_BOUNDARY,
            Some(b) if b.is_lowercase() && chars[p].is_uppercase() => score += BONUS_CAMEL,
            _ => {}
        }
        match prev {
            Some(q) if p == q + 1 => score += BONUS_CONSECUTIVE,
            Some(q) => score -= PENALTY_GAP_START + PENALTY_GAP_EXTENSION * (p - q - 2) as i64,
            None => {}
        }
        prev = Some(p);
    }
    Some(Match { score, positions })
}

/// All space-separated `query` terms against a package: the name first, and a term found only in the
/// description still counts, at a quarter of the weight. `None` when any term is found in neither.
pub fn score(query: &str, name: &str, description: &str) -> Option<Match> {
    let mut total = 0i64;
    let mut positions: Vec<usize> = Vec::new();
    let mut any = false;
    for term in query.split_whitespace() {
        any = true;
        if let Some(m) = match_term(term, name) {
            total += m.score;
            positions.extend(m.positions);
            let lname = name.to_lowercase();
            let lterm = term.to_lowercase();
            if lname == lterm {
                total += 200;
            } else if lname.starts_with(&lterm) {
                total += 60;
            }
        } else {
            total += match_term(term, description)?.score / 4;
        }
    }
    if !any {
        return Some(Match {
            score: 0,
            positions: Vec::new(),
        });
    }
    positions.sort_unstable();
    positions.dedup();
    // shorter names win among otherwise equal ones: `ripgrep` before `ripgrep-all`
    total -= name.chars().count() as i64 / 4;
    Some(Match {
        score: total,
        positions,
    })
}

/// The indices of `items` that match, best first. Ties keep the original order, so a sorted list stays
/// sorted. An empty query keeps everything in order.
pub fn rank(query: &str, items: &[(String, String)]) -> Vec<usize> {
    let mut hits: Vec<(i64, usize)> = items
        .iter()
        .enumerate()
        .filter_map(|(i, (name, desc))| score(query, name, desc).map(|m| (m.score, i)))
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    hits.into_iter().map(|(_, i)| i).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(items: &[&str], q: &str) -> Vec<String> {
        let v: Vec<(String, String)> = items
            .iter()
            .map(|n| (n.to_string(), String::new()))
            .collect();
        rank(q, &v)
            .into_iter()
            .map(|i| items[i].to_string())
            .collect()
    }

    #[test]
    fn letters_must_appear_in_order_but_not_together() {
        assert!(score("ffx", "firefox", "").is_some());
        assert!(score("fxf", "firefox", "").is_none());
        assert!(score("zzz", "firefox", "").is_none());
        let m = score("ffx", "firefox", "").unwrap();
        assert_eq!(m.positions, vec![0, 4, 6]);
    }

    #[test]
    fn an_exact_name_then_a_prefix_come_first() {
        assert_eq!(
            names(&["ripgrep-all", "ripgrep", "grep-rip", "ripper"], "ripgrep")[..2],
            ["ripgrep", "ripgrep-all"]
        );
        assert_eq!(
            names(&["xfirefox", "firefox-esr", "firefox"], "firefox")[0],
            "firefox"
        );
    }

    #[test]
    fn a_word_start_beats_a_buried_match() {
        let r = names(&["a-b-grep", "xxgrepxx"], "grep");
        assert_eq!(r[0], "a-b-grep");
    }

    #[test]
    fn smart_case_and_several_terms() {
        assert!(score("Fire", "firefox", "").is_none());
        assert!(score("fire", "Firefox", "").is_some());
        assert!(score("fire fox", "firefox", "").is_some());
        assert!(score("fire bar", "firefox", "").is_none());
    }

    #[test]
    fn the_description_counts_but_ranks_below_the_name() {
        let items = vec![
            ("alpha".to_string(), "a fast browser".to_string()),
            ("browser-x".to_string(), "something".to_string()),
        ];
        let r = rank("browser", &items);
        assert_eq!(r, vec![1, 0]);
        assert!(score("browser", "alpha", "a fast browser")
            .unwrap()
            .positions
            .is_empty());
    }

    #[test]
    fn an_empty_query_keeps_everything_in_order() {
        assert_eq!(names(&["b", "a", "c"], ""), vec!["b", "a", "c"]);
        assert_eq!(names(&["b", "a", "c"], "   "), vec!["b", "a", "c"]);
    }
}
