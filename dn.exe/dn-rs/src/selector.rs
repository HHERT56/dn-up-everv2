use std::collections::BTreeSet;

/// Parses expressions like: "1-6 !4", "1-6 -2-3", "all !4,5", "!4", "1,3,5"
/// Returns 1-based indices within 1..=total.
pub fn parse_selection(expr: &str, total: usize) -> Vec<usize> {
    if total == 0 {
        return Vec::new();
    }
    let expr = expr.trim().to_lowercase();
    if expr.is_empty() || expr == "all" {
        return (1..=total).collect();
    }

    let mut include = BTreeSet::new();
    let mut exclude = BTreeSet::new();
    let mut has_positive = false;

    for group in expr.split_whitespace() {
        let (group_neg, group_body) = if let Some(rest) = group.strip_prefix('!') {
            (true, rest)
        } else if let Some(rest) = group.strip_prefix('-') {
            (true, rest)
        } else {
            (false, group)
        };

        for raw in group_body.split(',') {
            let token = raw.trim();
            if token.is_empty() {
                continue;
            }
            let (is_neg, body) = if let Some(rest) = token.strip_prefix('!') {
                (true, rest)
            } else if let Some(rest) = token.strip_prefix('-') {
                (true, rest)
            } else {
                (group_neg, token)
            };

            if body.is_empty() {
                continue;
            }

            if body == "all" {
                if is_neg {
                    exclude.extend(1..=total);
                } else {
                    has_positive = true;
                    include.extend(1..=total);
                }
                continue;
            }

            if let Some((a, b)) = body.split_once('-') {
                if let (Ok(x), Ok(y)) = (a.parse::<usize>(), b.parse::<usize>()) {
                    let (lo, hi) = if x <= y { (x, y) } else { (y, x) };
                    let range = lo.max(1)..=hi.min(total);
                    if is_neg {
                        exclude.extend(range);
                    } else {
                        has_positive = true;
                        include.extend(range);
                    }
                }
            } else if let Ok(k) = body.parse::<usize>() {
                if k >= 1 && k <= total {
                    if is_neg {
                        exclude.insert(k);
                    } else {
                        has_positive = true;
                        include.insert(k);
                    }
                }
            }
        }
    }

    let base: BTreeSet<usize> = if has_positive {
        include
    } else {
        (1..=total).collect()
    };

    base.difference(&exclude).copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ranges_and_exclusions() {
        assert_eq!(parse_selection("1-6 !4", 10), vec![1, 2, 3, 5, 6]);
        assert_eq!(parse_selection("1-6 -4", 10), vec![1, 2, 3, 5, 6]);
        assert_eq!(parse_selection("1-6 !2-3", 10), vec![1, 4, 5, 6]);
        assert_eq!(parse_selection("all !4,5", 6), vec![1, 2, 3, 6]);
        assert_eq!(parse_selection("all -4,5", 6), vec![1, 2, 3, 6]);
        assert_eq!(parse_selection("1-6 !2-3,5", 6), vec![1, 4, 6]);
        assert_eq!(parse_selection("!4,5", 6), vec![1, 2, 3, 6]);
        assert_eq!(parse_selection("1,3,5", 6), vec![1, 3, 5]);
        assert_eq!(parse_selection("1-6, !4", 6), vec![1, 2, 3, 5, 6]);
        assert_eq!(parse_selection("!4", 5), vec![1, 2, 3, 5]);
        assert_eq!(parse_selection("-4", 5), vec![1, 2, 3, 5]);
    }
}
