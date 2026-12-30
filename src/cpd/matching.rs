//! Exact repeated token sequences. Each file ends with its own unique token.
use std::cmp::Reverse;

// Rank suffixes by doubling the known prefix length. Zero denotes past the end.
// The arbitrary ordering of interned token IDs only affects the traversal order.
fn suffixes(tokens: &[usize]) -> Vec<usize> {
    let n = tokens.len();
    let mut order: Vec<_> = (0..n).collect();
    let mut rank = tokens.to_vec();
    let mut next = vec![0; n];
    let mut width = 1;
    loop {
        let key = |i: usize| (rank[i], rank.get(i + width).copied().unwrap_or(0));
        order.sort_unstable_by_key(|&i| key(i));
        let mut class = 0;
        let mut previous = None;
        for &i in &order {
            let pair = key(i);
            if previous != Some(pair) {
                class += 1;
                previous = Some(pair);
            }
            next[i] = class;
        }
        if class == n {
            break;
        }
        std::mem::swap(&mut rank, &mut next);
        width *= 2;
    }
    order
}

// Kasai's algorithm reuses the preceding match minus its first token.
fn common_prefixes(tokens: &[usize], order: &[usize]) -> Vec<usize> {
    let mut rank = vec![0; order.len()];
    for (r, &i) in order.iter().enumerate() {
        rank[i] = r;
    }
    let mut lengths = vec![0; order.len()];
    let mut length = 0;
    for (i, r) in rank.into_iter().enumerate() {
        if r == 0 {
            length = 0;
            continue;
        }
        let j = order[r - 1];
        // A unique final token guarantees distinct suffixes diverge before EOF.
        while tokens[i + length] == tokens[j + length] {
            length += 1;
        }
        lengths[r] = length;
        length = length.saturating_sub(1);
    }
    lengths
}

pub(super) fn duplicates(tokens: &[usize], minimum: usize) -> Vec<(usize, Vec<usize>)> {
    let order = suffixes(tokens);
    let lengths = common_prefixes(tokens, &order);
    let mut result = Vec::new();
    // A contiguous suffix interval shares a prefix. Closing a nested interval
    // preserves shorter matches with more locations than the longer block.
    let mut stack: Vec<(usize, usize)> = Vec::new();
    for (right, length) in lengths.into_iter().chain([0]).enumerate().skip(1) {
        let mut start = right - 1;
        while let Some(&(left, size)) = stack.last() {
            if size <= length {
                break;
            }
            stack.pop();
            start = left;
            let group = &order[left..right];
            // If all predecessors agree this is the tail of a longer match.
            let first = group[0];
            if first != 0
                && group
                    .iter()
                    .all(|&i| i != 0 && tokens[i - 1] == tokens[first - 1])
            {
                continue;
            }
            let mut sites = group.to_vec();
            sites.sort_unstable();
            let mut end = 0;
            sites.retain(|&i| {
                if i < end {
                    return false;
                }
                end = i + size;
                true
            });
            if sites.len() >= 2 {
                result.push((size, sites));
            }
        }
        if length >= minimum && stack.last().is_none_or(|&(_, size)| size < length) {
            stack.push((start, length));
        }
    }
    result.sort_unstable_by_key(|(size, sites)| (Reverse(*size), sites[0]));
    result
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exhaustive_short_sequences() {
        for n in 0..=9 {
            for bits in 0..1 << n {
                let mut t: Vec<usize> = (0..n).map(|i| 1 + ((bits >> i) & 1usize)).collect();
                t.push(3);
                let mut order: Vec<_> = (0..t.len()).collect();
                order.sort_by_key(|&i| &t[i..]);
                assert_eq!(suffixes(&t), order);
                let expected: Vec<_> = std::iter::once(0)
                    .chain(order.windows(2).map(|w| {
                        t[w[0]..]
                            .iter()
                            .zip(&t[w[1]..])
                            .take_while(|(a, b)| a == b)
                            .count()
                    }))
                    .collect();
                assert_eq!(common_prefixes(&t, &order), expected);
                assert_eq!(duplicates(&t, 1), naive(&t, 1), "{t:?}");
            }
        }
    }

    // Independent brute force oracle for short inputs. A maximal group
    // has no shared token immediately before or after all its occurrences.
    fn naive(t: &[usize], minimum: usize) -> Vec<(usize, Vec<usize>)> {
        let mut groups = Vec::new();
        for size in minimum..=t.len() {
            let mut by_block = std::collections::HashMap::<_, Vec<usize>>::new();
            for (i, block) in t.windows(size).enumerate() {
                by_block.entry(block).or_default().push(i);
            }
            for mut sites in by_block.into_values() {
                let same_left = sites[0] > 0 && sites.iter().all(|&i| t[i - 1] == t[sites[0] - 1]);
                let same_right = sites
                    .iter()
                    .all(|&i| t.get(i + size) == t.get(sites[0] + size));
                if same_left || same_right {
                    continue;
                }
                let mut next = 0;
                sites.retain(|&i| {
                    if i < next {
                        return false;
                    }
                    next = i + size;
                    true
                });
                if sites.len() > 1 {
                    groups.push((size, sites));
                }
            }
        }
        groups.sort_by_key(|(n, s)| (Reverse(*n), s[0]));
        groups
    }

    #[test]
    fn maximal_groups() {
        assert_eq!(duplicates(&[], 1), vec![]);
        assert_eq!(
            duplicates(&[1, 2, 3, 4, 1, 2, 3, 5, 1, 2, 6], 2),
            vec![(3, vec![0, 4]), (2, vec![0, 4, 8])]
        );
        assert_eq!(
            duplicates(&[4, 1, 2, 3, 4, 1, 2, 5], 1),
            vec![(3, vec![0, 4])]
        );
        assert_eq!(duplicates(&[1, 1, 1, 1, 2], 2), vec![(2, vec![0, 2])]);
        assert_eq!(
            duplicates(&[1, 2, 1, 3, 2, 4], 1),
            vec![(1, vec![0, 2]), (1, vec![1, 4])]
        );
    }
}
