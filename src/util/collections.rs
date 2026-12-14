/// Pushes `item` unless it's already present. Returns whether it was added.
pub fn add_unique<T: PartialEq>(list: &mut Vec<T>, item: T) -> bool {
    if list.contains(&item) {
        return false;
    }

    list.push(item);
    true
}

/// Removes every occurrence of `item`. Returns whether anything was removed.
pub fn remove_item<T: PartialEq>(list: &mut Vec<T>, item: &T) -> bool {
    let before = list.len();
    list.retain(|existing| existing != item);

    list.len() != before
}

#[cfg(test)]
#[path = "collections_tests.rs"]
mod tests;
