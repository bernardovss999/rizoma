//! Cópia ordenada que não mexe no vetor original (`Array.ts`).

pub fn copy_sorted<T: Clone>(values: &[T], mut compare: impl FnMut(&T, &T) -> std::cmp::Ordering) -> Vec<T> {
    let mut copy = values.to_vec();
    copy.sort_by(|left, right| compare(left, right));
    copy
}
